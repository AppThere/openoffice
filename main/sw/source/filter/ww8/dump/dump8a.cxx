/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


//#include <stdio.h>		// SEEK_SET
#include <string.h> 	// memset(), ...
#include <io.h> 		// access()


//#include "defs.hxx"
#include <tools/solar.h>
#include <sot/storage.hxx>
#include "ww8struc.hxx"
#include "ww8scan.hxx"
#include "ww8darr.hxx"
#include "ww8dout.hxx"

#define ASSERT( a, b ) ( (a)?(void)0:(void)(*pOut<<endl1<<"ASSERTION failed "<< __FILE__<<__LINE__<< b <<endl1) )


#define nWW8MaxListLevel 9

WW8ScannerBase* pSBase = 0;
//WW8PLCFMan* pPLCFMan = 0;

WW8Fib* 		   pWwFib = 0;
SvStorageRef*	   pxStor;
SvStorageStreamRef xStrm;
SvStorageStreamRef xTableStream;	// ist bei Ver6-7 mit xStrm identisch,
									// ansonsten entweder 0TABLE oder 1TABLE
SvStorageStreamRef xDataStream; 	// ist bei Ver6-7 mit xStrm identisch,
									// ansonsten DATA

typedef void (*FNDumpData)( void* );

sal_Bool DumpChar( sal_uInt8 c );
void DumpShortPlainText( WW8_CP nStartCp, long nTextLen, char* pName );
void DumpPlainText( WW8_CP nStartCp, long nTextLen, char* pName );
void DumpSprms( sal_uInt8 nVersion, SvStream& rSt, short nLen );


sal_Bool WW8ReadINT32( SvStream& rStrm, sal_Int32& rTarget )
{
      rStrm >> rTarget;
	  return sal_True;


	  SVBT32 nData;
      sal_Bool bOk = sal_True;
      if( 4 == rStrm.Read( &nData, 4 ) )
              rTarget = SVBT32ToUInt32( nData );
      else
              bOk = sal_False;
      return bOk;
}

sal_Bool WW8ReadINT16( SvStream& rStrm, sal_Int16& rTarget )
{
      rStrm >> rTarget;
	  return sal_True;


      SVBT16 nData;
      sal_Bool bOk = sal_True;
      if( 2 == rStrm.Read( &nData, 2 ) )
      {
              rTarget = SVBT16ToShort( nData );
      }
      else
              bOk = sal_False;
      return bOk;
}

sal_Bool WW8ReadBYTE( SvStream& rStrm, sal_uInt8& rTarget )
{
      rStrm >> rTarget;
	  return sal_True;


      SVBT8 nData;
      sal_Bool bOk = sal_True;
      if( 1 == rStrm.Read( &nData, 1 ) )
              rTarget = SVBT8ToByte( nData );
      else
              bOk = sal_False;
      return bOk;
}

sal_Bool WW8ReadUINT32( SvStream& rStrm, sal_uInt32& rTarget )
     { return WW8ReadINT32( rStrm, (sal_Int32&) rTarget ); }

sal_Bool WW8ReadUINT16( SvStream& rStrm, sal_uInt16& rTarget )
     { return WW8ReadINT16( rStrm, (sal_Int16&) rTarget ); }


static void Dump_LVL( sal_uInt16 nLevel )
{
	indent( *pOut, *xTableStream );

	long nStart, dxaSpace, dxaIndent;
	sal_uInt8 nfc, nFlags, ixchFollow, cbChpx, cbPapx;
	sal_uInt8 aOfsNumsXCH[nWW8MaxListLevel];
	*xTableStream >> nStart >> nfc >> nFlags;
	xTableStream->Read( aOfsNumsXCH, 9 );
	*xTableStream >> ixchFollow >> dxaSpace >> dxaIndent
		>> cbChpx >> cbPapx;
	xTableStream->SeekRel( 2 );

	*pOut << " Level: " << nLevel << endl1;
	*pOut << indent2 << "  Start: " << nStart
					<< " Fmt: " << (sal_uInt16)nfc
					<< " Follow: ";
	if( 0 == ixchFollow ) *pOut << "tab";
	else if( 1 == ixchFollow ) *pOut << "blank";
	else if( 2 == ixchFollow ) *pOut << "nothing";
	*pOut << endl1  << indent2<< "  dxSpace: " << dxaSpace
		<< " dxaIndent: " << dxaIndent << " LevelCharPos: ";

	for( sal_uInt8 x = 0; x < nWW8MaxListLevel; ++x )
		*pOut << (sal_uInt16)aOfsNumsXCH[ x ] << ", ";
	*pOut << endl1;

	if( cbPapx )
	{
		sal_uLong nXPos = xTableStream->Tell();
		DumpSprms( pWwFib->nVersion, *xTableStream, cbPapx );
		xTableStream->Seek( nXPos + cbPapx );
	}
	if( cbChpx )
	{
		sal_uLong nXPos = xTableStream->Tell();
		DumpSprms( pWwFib->nVersion, *xTableStream, cbChpx );
		xTableStream->Seek( nXPos + cbChpx );
	}

	sal_uInt16 nStrLen, nC;
	*xTableStream >> nStrLen;
	char* pStr = new char[ nStrLen+1 ], *p = pStr;
	while( nStrLen-- )
	{
		*xTableStream >> nC;
		if( 10 > nC ) nC += 0x30;
		*pStr++ = (char)nC;
	}
	*pStr = 0;
	*pOut << indent2 << "Str: \"" << p << '\"' << endl1 << endl1;
}

static void DumpNumList()
{
	if( pWwFib->lcbSttbListNames )
	{
		sal_uLong nOldPos = xTableStream->Tell();
		xTableStream->Seek( pWwFib->fcSttbListNames );

		*pOut << endl1;
		begin( *pOut, *xTableStream ) << "ListNames, Size ";

		sal_uInt16 nDummy;
		sal_uInt32 nCount;
		*xTableStream >> nDummy >> nCount;

		*pOut << nCount << ", Dummy: " << nDummy << endl1;

		*pOut << indent2;
		for( ; nCount; --nCount )
		{
			sal_uInt16 nLen, nC;
			*xTableStream >> nLen;
			char * pChar = new char[ nLen + 1 ], *p = pChar;
			while( nLen-- )
			{
				*xTableStream >> nC;
				*pChar++ = (char)nC;
			}
			*pChar = 0;
			*pOut << '\"' << p << '\"';
			if( 1 < nCount ) *pOut << ", ";
			delete p;
		}
		*pOut << endl1;

		end( *pOut, *xTableStream ) << "ListNames" << endl1;
		xTableStream->Seek( nOldPos );
	}

	if( pWwFib->lcbPlcfLst )
	{
		sal_uLong nOldPos = xTableStream->Tell();
		xTableStream->Seek( pWwFib->fcPlcfLst );

		*pOut << endl1;
		begin( *pOut, *xTableStream ) << "LiST Data on File, Size ";

		sal_uInt16 nCount;
		*xTableStream >> nCount;
		*pOut << nCount << endl1;

		sal_uLong nLVLPos = pWwFib->fcPlcfLst + ( nCount * 0x1c ) + 2;

		// 1.1 alle LST einlesen
		for( sal_uInt16 nList = 0; nList < nCount; nList++ )
		{
			indent( *pOut, *xTableStream );

			sal_uInt8 nByte;
			sal_uInt32 nLstId, nTplId;
			*xTableStream >> nLstId >> nTplId;

			sal_uInt16 aStyleIdArr[ nWW8MaxListLevel ];
			for( sal_uInt16 nLevel = 0; nLevel < nWW8MaxListLevel; nLevel++ )
				*xTableStream >> aStyleIdArr[ nLevel ];
			*xTableStream >> nByte;
			xTableStream->SeekRel( 1 );		// Dummy ueberlesen

			*pOut << "ListId: " << nLstId
				<< " TemplateId " << nTplId << endl1
				<< indent2 << " StyleIds: ";
			for( nLevel = 0; nLevel < nWW8MaxListLevel; nLevel++ )
				*pOut << aStyleIdArr[ nLevel ] << ", ";

			*pOut << endl1;
			if( 1 & nByte ) *pOut << " <simple List>";
			if( 2 & nByte ) *pOut << " <restart at new section>";
			if( 3 & nByte ) *pOut << endl1;

			sal_uLong nTmpPos = xTableStream->Tell();
			xTableStream->Seek( nLVLPos );

			// 1.2 alle LVL aller aLST einlesen
			for( nLevel = 0; nLevel < ((1 & nByte) ? 1 : nWW8MaxListLevel); nLevel++ )
				Dump_LVL( nLevel );

			nLVLPos = xTableStream->Tell();
			xTableStream->Seek( nTmpPos );
		}

		end( *pOut, *xTableStream ) << "LiST Data on File" << endl1;
		xTableStream->Seek( nOldPos );
	}

	if( pWwFib->lcbPlfLfo )
	{
		sal_uLong nOldPos = xTableStream->Tell();
		xTableStream->Seek( pWwFib->fcPlfLfo );

		*pOut << endl1;
		begin( *pOut, *xTableStream ) << "List Format Override, Size ";

		sal_uInt32 nCount, nLstId;
		*xTableStream >> nCount;
		*pOut << nCount << endl1;

		sal_uLong nLVLPos = pWwFib->fcPlfLfo + ( nCount * 0x10 ) + 4;

		for( ; nCount; --nCount )
		{
			indent( *pOut, *xTableStream );

			sal_uInt8 nLevels;
			*xTableStream >> nLstId;
			xTableStream->SeekRel( 8 );
			*xTableStream >> nLevels;
			xTableStream->SeekRel( 3 );

			*pOut << "ListId: " << nLstId
				<< " Override Levels: " << (sal_uInt16)nLevels << endl1;

			sal_uLong nTmpPos = xTableStream->Tell();
			xTableStream->Seek( nLVLPos );

			for( sal_uInt8 nLvl = 0; nLvl < nLevels; ++nLvl )
			{
				sal_uInt32 nStartAt;
				sal_uInt8 nFlags;
				do {
					*xTableStream >> nFlags;
				} while( 0xFF == nFlags  );
				xTableStream->SeekRel( -1 );

				indent( *pOut, *xTableStream );
				*xTableStream >> nStartAt >> nFlags;
				xTableStream->SeekRel( 3 );

				if( nFlags & 0x10 ) *pOut << "<Override start>";
				if( nFlags & 0x20 ) *pOut << "<Override formattting>";
				if( nFlags & 0x30 ) *pOut << endl1;

				if( nFlags & 0x20 )
					Dump_LVL( nFlags & 0x0F );
			}
			nLVLPos = xTableStream->Tell();
			xTableStream->Seek( nTmpPos );
		}

		end( *pOut, *xTableStream ) << "List Format Override" << endl1 << endl1;
		xTableStream->Seek( nOldPos );
	}
}

static void DumpBookLow()
{
	*pOut << begin2 << "Bookmarks Low" << endl1;
	*pOut << indent2 <<"Start:  Adr " << hex6 << pWwFib->fcPlcfbkf
		 << ", Len: " << pWwFib->lcbPlcfbkf << endl1;
	*pOut << indent2 << "End:    Adr " << hex6 << pWwFib->fcPlcfbkl
		 << ", Len: " << pWwFib->lcbPlcfbkl << endl1;
	*pOut << indent2 << "Strings: Adr " << hex6 << pWwFib->fcSttbfbkmk
		 << ", Len: " << pWwFib->lcbSttbfbkmk << endl1;
	*pOut << endl1;

	WW8PLCFspecial aStarts( &xStrm, pWwFib->fcPlcfbkf, pWwFib->lcbPlcfbkf, 4 );
	WW8PLCFspecial aEnds(	&xStrm, pWwFib->fcPlcfbkl, pWwFib->lcbPlcfbkl, 0, -1, sal_True );

	sal_uInt16 i = 0;
	while( 1 ){
		long nStart = aStarts.GetPos( i );
		if( nStart >= LONG_MAX )
			break;

		*pOut << indent2 << i << ".StartCp: " << hex6 << nStart;

		const void* p = aStarts.GetData( i );
		if( p ){
			*pOut << ", EndIdx: ";
			sal_uInt16 nEndIdx = *((sal_uInt16*)p);
			*pOut << nEndIdx;
			long nEnd = aEnds.GetPos( nEndIdx );
			*pOut << ", End: " << hex6 << nEnd << hex
				  << ", Len: " << nEnd - nStart << dec;
		}else{
			*pOut << " aStarts.GetData() ging schief.";
		}

		*pOut << endl1;
		i++;
	}
	*pOut << end2 << "Bookmarks Low" << endl1 << endl1;
}

static void DumpBookHigh()
{
	WW8PLCFx_Book aBook( &xStrm, &xTableStream, *pWwFib, 0 );
	if( !aBook.GetIMax() ){
		*pOut << indent1 << "No Bookmarks" << endl1 << endl1;
		return;
	}

	*pOut << indent1 << begin1 << "Bookmarks High" << endl1;

	sal_uInt16 i = 0;
	while( 1 )
	{
		long nPos = aBook.Where();
		if( nPos >= LONG_MAX )
			break;
		*pOut << indent2 << i << ". Cp:" << hex6 << nPos << dec;
		*pOut << ( ( aBook.GetIsEnd() ) ? " Ende  " : " Anfang" );
		*pOut << " Handle: " << aBook.GetHandle();
//		*pOut << " Len: " << hex4 << aBook.GetLen() << dec;
		ByteString sName( *aBook.GetName(), RTL_TEXTENCODING_MS_1252 );
		if( sName.Len() )
			*pOut << " Name: " << sName.GetBuffer() << endl1;
		else
			*pOut << endl1;
		aBook++;
		i++;
	}
	*pOut << end2 << "Bookmarks High" << endl1 << endl1;
}

static sal_Bool DumpField3( WW8PLCFspecial& rPlc )
{
	WW8FieldDesc aF;

	sal_Bool bOk = WW8GetFieldPara( pWwFib->nVersion, rPlc, aF );
	if( !bOk )
	{
		*pOut << "       " << indent1 << "no WW8GetFieldPara()" << endl1;
		return sal_False;
	}
	*pOut << "       " << indent1 << begin1 << "Field Cp: " << hex
		  << aF.nSCode << ", Len: " << aF.nLCode << "; Cp: " << aF.nSRes
		  << ", Len: "<< aF.nLRes << ", Typ: " << dec << (sal_uInt16)aF.nId
		  << ", Options: " << hex << (sal_uInt16)aF.nOpt;
	if( aF.bCodeNest )
		*pOut << " Code Nested";
	if( aF.bResNest )
		*pOut << " Result Nested";
	*pOut << endl1;
	DumpShortPlainText( aF.nSCode, aF.nLCode, "Code" );
	DumpShortPlainText( aF.nSRes, aF.nLRes, "Result" );
	*pOut << "       " << end1 << "Field" << endl1;
	return sal_True;
}

static sal_Bool DumpField2( WW8PLCFspecial& rPlc )
{
	WW8_CP nSCode, nECode, nSRes, nERes;
	void* pData;
	if( !rPlc.Get( nSCode, pData ) )				// Ende des Plc1 ?
		return sal_False;
	rPlc++;

	if( ((sal_uInt8*)pData)[0] != 19 ){
		*pOut << "Field Error, " << (sal_uInt16)((sal_uInt8*)pData)[0] << endl1;
		return sal_True;	// nicht abbrechen
	}

	*pOut << "       " << indent1 << begin1 << "Field" << " Cp: " << hex
		  << nSCode << " Typ: " << dec << (sal_uInt16)((sal_uInt8*)pData)[1] << endl1;

	if( !rPlc.Get( nECode, pData ) )			// Ende des Plc1 ?
		return sal_False;

	DumpShortPlainText( nSCode, nECode - nSCode, "Code" );  // Code, bei nested abgeschnitten
	nSRes = nECode; 							// Default


	while( ((sal_uInt8*)pData)[0] == 19 ){			// immer noch neue (nested) Anfaenge ?
		DumpField2( rPlc ); 					// nested Field im Beschreibungsteil
		if( !rPlc.Get( nSRes, pData ) ) 		// Ende des Plc1 ?
			return sal_False;
	}

	if( ((sal_uInt8*)pData)[0] == 20 ){				// Field Separator ?
		rPlc++;
		*pOut << "       " << indent1 << "Field Seperator" << " Cp: " << hex << nSRes
			  << ", Flags = 0x" << hex << (sal_uInt16)((sal_uInt8*)pData)[1] << dec << endl1;
		if( !rPlc.Get( nERes, pData ) ) 		// Ende des Plc1 ?
			return sal_False;

		while( ((sal_uInt8*)pData)[0] == 19 ){		// immer noch neue (nested) Anfaenge ?
			DumpField2( rPlc ); 				// nested Field im Resultatteil
			if( !rPlc.Get( nERes, pData ) ) 	// Ende des Plc1 ?
				return sal_False;
		}
		DumpShortPlainText( nSRes, nERes - nSRes, "Result" );   // Result, bei nested incl. nested Field

	}else{
		nERes = nSRes;							// Kein Result vorhanden
	}

	rPlc++;
	if( ((sal_uInt8*)pData)[0] == 21 ){				// Field Ende ?
		*pOut << "       " << end1 << " Field " << " Cp: " << hex << nERes
			  << ", Flags = 0x" << hex << (sal_uInt16)((sal_uInt8*)pData)[1] << dec << endl1;
	}else{
		*pOut << "       Unknown Field Type" << endl1;
		*pOut << "       " << end1 << " Field " << endl1;
	}

	return sal_True;
}

static void DumpField1( WW8_FC nPos, long nLen, char* pName )
{
	if( !nLen )
	{
		*pOut << pName << ": No Fields" << endl1 << endl1;
		return;
	}

	WW8PLCFspecial aPlc( &xTableStream, nPos, nLen, 2 );

	*pOut << hex6 << nPos << dec2 <<  ' ' << indent1 << begin1;
	*pOut << "Plc." << pName << ", Len: ";
	*pOut << nLen << ", ca. " << aPlc.GetIMax()/3 << " Elements"

			<< " Idx: " << (long)aPlc.GetIdx()
			<< " IMax: " << aPlc.GetIMax()

			<< endl1;

//	while( DumpField2( aPlc ) ){}
	while( (long)aPlc.GetIdx() < aPlc.GetIMax() )
	{
		DumpField3( aPlc );
		aPlc++;
	}

	end( *pOut, *xStrm ) << "Plcx." << pName << endl1 << endl1;
}


//-----------------------------------------
static void DumpFonts()
{
	WW8Fonts aFonts( *xTableStream, *pWwFib );

	sal_uInt16 i;

	*pOut << endl1;
	*pOut << 'T' << hex6 << pWwFib->fcSttbfffn << dec2 << ' ' << indent1 << begin1 << "FFNs" << endl1;

	ByteString sOut;

	for( i=0; i<aFonts.GetMax(); i++){
		// const
		WW8_FFN* p = (WW8_FFN*)aFonts.GetFont( i );

		sOut = ByteString( p->sFontname, RTL_TEXTENCODING_MS_1252 );
		*pOut << "Id:" << i << " Name:\"" << sOut.GetBuffer() << '"';    // Name
		if( p->ibszAlt )					// gibt es einen alternativen Font ?
		{
			sOut = ByteString( p->sFontname.Copy( p->ibszAlt ),
								RTL_TEXTENCODING_MS_1252 );
			*pOut << ", Alternativ:" << '"' << sOut.GetBuffer() << '"';
		}
		*pOut << ", PitchRequest:" << (short)p->prg << ", TrueType:" << (short)p->fTrueType;
		*pOut << ", FontFamily:" << (short)p->ff;
		*pOut << ", BaseWeight:" << p->wWeight;
		*pOut << ", CharacterSet:" << (short)p->chs;
		*pOut << endl1;
	}
	*pOut << "       " << end1 << "FFNs" << endl1 << endl1;
}


//-----------------------------------------
//			class DFib
//-----------------------------------------



//			class DStyle
//-----------------------------------------


//-----------------------------------------
//		universelle Hilfsroutinen
//-----------------------------------------


{
	if( nLen <= 0 )
		return;

void DumpSprms( sal_uInt8 nVersion, SvStream& rSt, short nLen )
{
	if( nLen <= 1 || rSt.IsEof() ){
		return;
	}
	begin( *pOut, rSt ) << "Sprms" << endl1;
	while ( nLen > 1 )
	{
		nLen = DumpSprm( nVersion, rSt, nLen );
	}
	end( *pOut, rSt ) << "Sprms" << endl1;
}

// DumpMemSprm() dumpt ein 2-Byte-Sprm, der im WW8_PCD eingebaut ist
static void DumpMemSprm( sal_uInt8 nVersion, sal_Int16* pSprm )
{
	sal_uInt8* p = (sal_uInt8*)pSprm;
	sal_uInt16 nId = WW8GetSprmId( nVersion, p, 0 );

	*pOut << (sal_uInt16)p[0];						// Ausgabe: Token in Dez
	*pOut << '/' << WW8GetSprmSizeBrutto( nVersion, p, &nId );   // Laenge incl. alles in Dez
	*pOut << '/' << WW8GetSprmSizeNetto(  nVersion, p, &nId );    // Laenge excl Token in Dez

	*pOut << " = " << WW8GetSprmDumpInfo( nId ).pName;

	*pOut << " 0x" << hex2 << *(p + 1);
}


//-----------------------------------------
//			Hilfsroutinen: SEPX
//-----------------------------------------
void DumpSepx( sal_uInt8 nVersion, long nPos )
{
	sal_uInt16 nLen;
	xStrm->Seek( nPos );
	begin( *pOut, *xStrm ) << "Sepx, Len: ";
	xStrm->Read( &nLen, 2 );
	*pOut << nLen << endl1;

	DumpSprms( nVersion, *xStrm, nLen );

	end( *pOut, *xStrm ) << "Sepx" << endl1;
}


//-----------------------------------------
//	Hilfsroutinen: FKP.CHPX, FKP.PAPX
//-----------------------------------------
static void DumpPhe( WW8_PHE_Base& rPhe )
{
	if( rPhe.aBits1 == 0 && rPhe.nlMac == 0
		&& SVBT16ToShort( rPhe.dxaCol ) == 0
		&& SVBT16ToShort( rPhe.dyl ) == 0 )
	{
		*pOut << indent2 << "  empty PHE" << endl1;
	}
	else
	{
		*pOut << begin2 << "PHE" << endl1;
		*pOut << indent2 << "fSpare: " << ( rPhe.aBits1 & 0x1 );
		*pOut << ", fUnk: " << (( rPhe.aBits1 >> 1 ) & 1 );
		*pOut << ", fDiffLines: " << (( rPhe.aBits1 >> 2 ) & 1 );
		*pOut << ", unused: " << (( rPhe.aBits1 >> 3 ) & 0x1F )
			  << " (" << (short)(( rPhe.aBits1 >> 2 ) & 0x3F ) +
						 		(((short)rPhe.nlMac) << 8)
			  << ")";
		*pOut << ", nLines: " << (short)rPhe.nlMac << ',' << endl1;
		*pOut << indent2 << "dxaCol: " << (short)SVBT16ToShort( rPhe.dxaCol );
		if( rPhe.aBits1 & 0x4 )
		{
			*pOut << ", total height: " << (sal_uInt16)SVBT16ToShort( rPhe.dyl );
		}
		else
		{
			*pOut << ", height per line: " << (short)SVBT16ToShort( rPhe.dyl );
			*pOut << ", total height: " << rPhe.nlMac * (short)SVBT16ToShort( rPhe.dyl );
		}
		*pOut << endl1;
		*pOut << end2 << "PHE" << endl1;
	}
}

//typedef enum{ CHP=0, PAP, SEP, PLC_END }ePlcT;
static char* NameTab[PLCF_END+4]={ "chpx", "papx", "sepx", "head",
									"FootnoteRef", "EndnoteRef",
									"AnnotationRef" };

void DumpFkp( sal_uInt8 nVersion, long nPos, short nItemSize, ePLCFT ePlc )
{
	char nElem;

	xStrm->Seek( nPos+511 );
	xStrm->Read( &nElem, 1 );


	*pOut << 'D' << hex6 << nPos << dec2 << ' ' << indent1 << begin1 << "Fkp.";
	*pOut << NameTab[ePlc] << ", ";
	*pOut << (sal_uInt16)nElem << " Elements" << endl1;

	int i;
	WW8_FC aF[2];
	sal_uInt8 c;
	long nStartOfs = nPos + ( nElem + 1 ) * 4;	// bei dieser Pos faengt Offset-Array an
	short nOfs;
	WW8_PHE_Base aPhe;

	for( i=0; i<nElem; i++ )
	{
		xStrm->Seek( nPos + i * 4 );
		indent( *pOut, *xStrm );
		xStrm->Read( aF, sizeof( aF ) );			// lese 2 FCs

		xStrm->Seek( nStartOfs + i * nItemSize );
		xStrm->Read( &c, 1 );		// lese Word Offset ( evtl. Teil von BX )
		if( ePlc == PAP )
			xStrm->Read( &aPhe, sizeof( aPhe ) );

		nOfs= c * 2;							// -> Byte Offset
		xStrm->Seek( nPos + nOfs );
		xStrm->Read( &c, 1 );

		if( !c )
			xStrm->Read( &c, 1 );

		*pOut << "Fc: " << hex << aF[0] << ".." << aF[1];
		*pOut << " Cp: " << pSBase->WW8Fc2Cp( aF[0] )
			  << ".."    << pSBase->WW8Fc2Cp( aF[1] );
		*pOut << " Offset: " << nOfs << dec2;
		if ( nOfs )
		{
			switch ( ePlc )
			{
			case CHP:
				*pOut << ", Len: " << (short)c << endl1;
				DumpSprms( nVersion, *xStrm, (short)c );
				break;

			case PAP:
				short nLen = c * 2; 	// So weit bis zum naechsten !

				short nIStd;

				WW8ReadINT16( *xStrm, nIStd );

				*pOut << ", Len max: " << nLen << ", ID:" << nIStd << endl1;
				DumpSprms( nVersion, *xStrm, nLen - 2 );
				DumpPhe( aPhe );
				break;
			}
		}
		else
		{
			*pOut << dec2 << " No attribute" << endl1;
		}

	}
	end( *pOut, *xStrm ) << "Fkp." << NameTab[ePlc] << endl1;
}

//-----------------------------------------
//		WW8_DOP ( Document Properties )
//-----------------------------------------

//!!! WW8LoadDop gibt's jetzt auch in WW8scan.cxx
void DumpDop( WW8Fib& rFib )
{
	// nicht loeschen!
	xTableStream->Seek( rFib.fcDop );	// diese Aktion dient lediglich dazu, die
						// Positions-Ausgabe  der folgenden Anweisung
						// mit dem alten Dumper uebereinstimmen zu lassen.

//	*pOut << begin( *pOut, *xTableStream ) << "Dop, Size " << rFib.lcbDop << ", DefaultSize 84" << endl1;
	begin( *pOut, *xTableStream ) << "Dop, Size " << rFib.lcbDop << ", DefaultSize 84" << endl1;

	WW8Dop* pD = new WW8Dop( *xTableStream, rFib.nFib, rFib.fcDop, rFib.lcbDop );

	*pOut << indent2 << "fFacingPages : " << pD->fFacingPages << endl1;
	*pOut << indent2 << "fWidowControl : " << pD->fWidowControl << endl1;
	*pOut << indent2 << "fPMHMainDoc : " << pD->fPMHMainDoc << endl1;
	*pOut << indent2 << "grfSuppression : " << pD->grfSuppression << endl1;
	*pOut << indent2 << "fpc : " << pD->fpc << endl1;
	*pOut << indent2 << "grpfIhdt : " << pD->grpfIhdt << endl1;
	*pOut << indent2 << "rncFtn : " << pD->rncFtn << endl1;
	*pOut << indent2 << "nFtn : " << pD->nFtn << endl1;
	*pOut << indent2 << "fOutlineDirtySave : " << pD->fOutlineDirtySave << endl1;
	*pOut << indent2 << "fOnlyMacPics : " << pD->fOnlyMacPics << endl1;
	*pOut << indent2 << "fOnlyWinPics : " << pD->fOnlyWinPics << endl1;
	*pOut << indent2 << "fLabelDoc : " << pD->fLabelDoc << endl1;
	*pOut << indent2 << "fHyphCapitals : " << pD->fHyphCapitals << endl1;
	*pOut << indent2 << "fAutoHyphen : " << pD->fAutoHyphen << endl1;
	*pOut << indent2 << "fFormNoFields : " << pD->fFormNoFields << endl1;
	*pOut << indent2 << "fLinkStyles : " << pD->fLinkStyles << endl1;
	*pOut << indent2 << "fRevMarking : " << pD->fRevMarking << endl1;
	*pOut << indent2 << "fBackup : " << pD->fBackup << endl1;
	*pOut << indent2 << "fExactCWords : " << pD->fExactCWords << endl1;
	long nLen1 = nLen;
	xTableStream->Seek( nPos );

	*pOut << 'D' << hex6 << nPos << dec2 <<  ' ' << indent1 << begin1;
	*pOut << "PieceTable, Len: " << nLen << endl1;
	if( sizeof( WW8_PCD1 ) != 8 )
		*pOut << "!!! Alignment-Problem !!! sizeof( WW8_PCD1 ) != 8 !!! " << endl1;

	long i = 0;
	while (1){
		sal_uInt8 c;
		sal_Int16 cb;

		xTableStream->Read( &c, 1 );
		nLen1 --;
		if( c == 2 )
			break;
		xTableStream->Read( &cb, 2 );
		nLen1 -= 2;
		indent( *pOut, *xTableStream ) << "grpprl No. " << i << ", Len: " << cb << endl1;

		long nPos = xTableStream->Tell();
		DumpSprms( nVersion, *xTableStream, cb );					// Dumpe Sprms
		xTableStream->Seek( nPos + cb );			// gehe hinter grpprl
		nLen1 -= cb;
		i++;
//		*pOut << "       " << indent1 << "grpprl: " << cb << "Bytes ueberlesen";
//		*pOut << endl1;
	}
	sal_Int32 nLen2;
	xTableStream->Read( &nLen2, 4 );
	nLen1 -= 4;
	if( nLen1 != nLen2 )
		*pOut << "!!! nLen1 ( " << nLen1 << " ) != nLen2 ( " << nLen2 << " ) !"
			  << endl1;

	DumpPLCFPcd( nVersion, xTableStream->Tell(), nLen2 );

	end( *pOut, *xTableStream ) << "PieceTable" << endl1 << endl1;
}

//-----------------------------------------
//	  PLCF.CHPX, PLCF.PAPX, PLCF.SEPX
//-----------------------------------------

static void DumpPLCF( long nPos, long nLen, ePLCFT ePlc )
{
	static int __READONLY_DATA WW8FkpSizeTabVer6[ PLCF_END ] = {
													1,  7, 0 /*, 0, 0, 0*/ };
	static int __READONLY_DATA PlcSizeTabVer6[ PLCF_END+4 ] = {
													2, 2, 12, 0, 2, 2, 20 };

	static int __READONLY_DATA WW8FkpSizeTabVer8[ PLCF_END ] = {
													1, 13, 0 /*, 0, 0, 0*/ };
	static int __READONLY_DATA PlcSizeTabVer8[ PLCF_END+4 ] = {
													4, 4, 12, 0, 2, 2, 30 };

	const int* pFkpSizeTab;
	const int* pPlcSizeTab;

	switch( pWwFib->nVersion )
	{
	case 6:
	case 7: pFkpSizeTab = WW8FkpSizeTabVer6;
			pPlcSizeTab = PlcSizeTabVer6;
			break;
	case 8: pFkpSizeTab = WW8FkpSizeTabVer8;
			pPlcSizeTab = PlcSizeTabVer8;
			break;
	default:// Programm-Fehler!
					/*
						ACHTUNG: im FILTER nicht "sal_False" sondern "!this()" schreiben,
											da sonst Warning unter OS/2
					*/
					ASSERT( sal_False, "Es wurde vergessen, nVersion zu kodieren!" );
					return;
	}

//	SvStream* pSt = (SEP == ePlc) ? &xTableStream : &xStrm;
	SvStream* pSt = &xTableStream;

	WW8PLCF aPlc( pSt, nPos, nLen, pPlcSizeTab[ ePlc ] );

	*pOut << 'T' << hex6 << nPos << dec2 <<  ' ' << indent1 << begin1;
	*pOut << "Plcx." << NameTab[ePlc] << ", Len: ";
	*pOut << nLen << ", " << aPlc.GetIMax() << " Elements" << endl1;

	int i;
	for( i=0; i<aPlc.GetIMax(); i++ )
	{
		long start, ende;
		void* pData;
		aPlc.Get( start, ende, pData );
		*pOut << indent2 << "Plcx." << NameTab[ePlc];
		switch( ePlc ){
		case SEP: {
						*pOut << " Cp: " << hex << start << ".." << ende ;
						long nPo = *((long*)((char*)pData+2));
					if( nPo == 0xffffffffL )
						{
						  *pOut << " Empty" << endl1;
					}
						else
						{
							*pOut << ", Sepx-Position: " << nPo << dec << endl1;
						DumpSepx( pWwFib->nVersion, nPo );
					}
				  }
				  break;
		case CHP:
		case PAP: {
						*pOut << " Fc: " << hex << start << ".." << ende ;
						long nPo;
						switch( pWwFib->nVersion )
						{
						case 6:
						case 7: nPo = *((sal_uInt16*)pData);
										break;
						case 8: nPo = *((sal_uInt32*)pData);
										break;
						default:// Programm-Fehler!
										/*
											ACHTUNG: im FILTER nicht "sal_False" sondern "!this()" schreiben,
																da sonst Warning unter OS/2
										*/
										ASSERT( sal_False, "Es wurde vergessen, nVersion zu kodieren!" );
										return;
						}

					nPo <<= 9;
					*pOut << ", Offset: " << nPo << dec << endl1;
					DumpFkp( pWwFib->nVersion, nPo, pFkpSizeTab[ ePlc ], ePlc );
				  }
				  break;

		case PLCF_END+0:
				  *pOut << " Cp: " << hex << start << ".." << ende << dec << endl1;
				  break;

		case PLCF_END+1:
		case PLCF_END+2:
			{
				*pOut << " Cp: " << hex << start;
				sal_uInt16 nFlags= *((sal_uInt16*)pData);
				*pOut << ", Flags: 0x" << nFlags << dec << endl1;
			}
			break;

		case PLCF_END+3:
			{
				*pOut << " Cp: " << hex << start << ", Initial: \"";
				const char* p = (char*)pData;
				sal_uInt8 n = *p++;
				while( n-- )
				{
					if( 8 == pWwFib->nVersion )
						++p;
					*pOut << *p++;
				}

				long nBkmkId;
				sal_uInt16 nId;
				if( 8 == pWwFib->nVersion )
				{
					nId = SVBT16ToShort( ((WW8_ATRD*)pData)->ibst );
					nBkmkId = SVBT32ToUInt32( ((WW8_ATRD*)pData)->ITagBkmk );
				}
				else
				{
					nId = SVBT16ToShort( ((WW67_ATRD*)pData )->ibst );
					nBkmkId = SVBT32ToUInt32( ((WW67_ATRD*)pData )->ITagBkmk );
				}

				*pOut << "\", AutorId: " << hex << nId
					  << " BkmkId: " << nBkmkId << dec <<endl1;
			}
			break;

		}
		aPlc++;
	}
	end( *pOut, *xTableStream ) << "Plcx." << NameTab[ePlc] << endl1 << endl1;
}

//-----------------------------------------
//				Text ohne Attribute
//-----------------------------------------

static void DumpPlainText1( WW8_CP nStartCp, long nTextLen )
{
	long l;
	sal_uInt8 c;


	xStrm->Seek( pSBase->WW8Cp2Fc( nStartCp ) );

	for (l=0; l<nTextLen; l++)
	{
		xStrm->Read( &c, sizeof(c) );
		if ( DumpChar( c ) )
		{
			*pOut << endl1;
			indent( *pOut, *xStrm );
		}
//		DumpChar( c );
	}
}

void DumpShortPlainText( WW8_CP nStartCp, long nTextLen, char* pName )
{
	indent( *pOut, *xStrm ) << pName << " PlainText: Cp: "
									<< hex << nStartCp
									<< ".." << nStartCp + nTextLen << dec
									<< " :\"";
	DumpPlainText1( nStartCp, nTextLen );
	*pOut << "\"" << endl1;
}

void DumpPlainText( WW8_CP nStartCp, long nTextLen, char* pName )
{
	begin( *pOut, *xStrm ) << pName << " Text: Cp: " << hex << nStartCp
									<< ".." << nStartCp + nTextLen << dec
									<< endl1;
	indent( *pOut, *xStrm );
	DumpPlainText1( nStartCp, nTextLen );
	*pOut << endl1;
	end( *pOut, *xStrm ) << pName << " Text" << endl1;
}

//-----------------------------------------
//				Text mit Attributen
//-----------------------------------------

sal_Bool DumpChar( sal_uInt8 c )
{
	if ( ( c >= 32 ) && ( c <= 127 ) ){
		*pOut << c;
		return sal_False;
	}else{
		switch (c){
	if( !nLen ) return;

	WW8PLCF aPlc( &xTableStream, nPos , nLen, nStruct );

	*pOut << 'T' << hex6 << nPos << dec2 <<  ' ' << indent1 << begin1;
	*pOut << "Plc." << pName << " Text, Len: ";
	*pOut << nLen << ", " << aPlc.GetIMax() << " Elements" << endl1;

	int i;
	for( i=0; i < aPlc.GetIMax(); ++i )
	{
		WW8_CP start, ende;
		WW8_FC start2, ende2;
		void* pData;
		aPlc.Get( start, ende, pData );
		start2 = pSBase->WW8Cp2Fc(start + nOfs );
		ende2 =  pSBase->WW8Cp2Fc(ende + nOfs );

		*pOut << "       " << indent1 << "Plcx." << pName;
		*pOut << " Cp: " << hex << start << ".." << ende;
		*pOut << " entspricht Fc: " << start2 << ".." << ende2 << dec << endl1;

		DumpPlainText( nOfs + start, ende - start - 1, pName );

		if( pOutFnc )
			(*pOutFnc)( pData );
		aPlc++;
	}
	end( *pOut, *xTableStream ) << "Plcx." << pName << endl1 << endl1;
}

void DumpHeader( WW8ScannerBase* pBase )
{
	DumpPlcText( pWwFib->fcPlcfhdd,
				 pWwFib->lcbPlcfhdd,
				 pWwFib->ccpText + pWwFib->ccpFtn,
				 "Header/Footer", pBase );
}

static void DumpFootnotes( WW8ScannerBase* pBase )
{
	if( !pWwFib->lcbPlcffndRef ){
		*pOut << "No Footnotes" << endl1 << endl1;
		return;
	}

	DumpPLCF( pWwFib->fcPlcffndRef,
			  pWwFib->lcbPlcffndRef,
			  ePLCFT(/*FNR*/PLCF_END + 1) );
	DumpPlcText( pWwFib->fcPlcffndTxt,
				 pWwFib->lcbPlcffndTxt,
				 pWwFib->ccpText,
				 "FootNote" , pBase );
}

static void DumpEndnotes( WW8ScannerBase* pBase )
{
	if( !pWwFib->lcbPlcfendRef ){
		*pOut << "No Endnotes" << endl1 << endl1;
		return;
	}

	DumpPLCF( pWwFib->fcPlcfendRef,
			  pWwFib->lcbPlcfendRef,
			  ePLCFT(/*ENR*/PLCF_END + 2) );
	DumpPlcText( pWwFib->fcPlcfendTxt,
				 pWwFib->lcbPlcfendTxt,
				 pWwFib->ccpText + pWwFib->ccpFtn
					+ pWwFib->ccpHdr + pWwFib->ccpAtn,
				 "EndNote", pBase );
}

static void DumpAnnotations( WW8ScannerBase* pBase )
{
	if( !pWwFib->lcbPlcfandRef ){
		*pOut << "No Annotations" << endl1 << endl1;
		return;
	}

	DumpPLCF( pWwFib->fcPlcfandRef,
			  pWwFib->lcbPlcfandRef,
			  ePLCFT(/*ENR*/PLCF_END + 3) );
	DumpPlcText( pWwFib->fcPlcfandTxt,
				 pWwFib->lcbPlcfandTxt,
				 pWwFib->ccpText + pWwFib->ccpFtn
					+ pWwFib->ccpHdr,
				 "Annotation", pBase );
}


static void DumpTextBoxs( WW8ScannerBase* pBase )
{
	if( pWwFib->lcbPlcftxbxTxt )
	{
		DumpPlcText( pWwFib->fcPlcftxbxTxt,
					 pWwFib->lcbPlcftxbxTxt,
					 pWwFib->ccpText + pWwFib->ccpFtn
						+ pWwFib->ccpHdr + pWwFib->ccpAtn + pWwFib->ccpEdn,
					 "TextBoxes", pBase,
					 8 == pWwFib->nVersion ? 22 : 0, &DumpTxtStoryEntry );
	}
	else
		*pOut << "No Textboxes" << endl1 << endl1;

	if( pWwFib->lcbPlcfHdrtxbxTxt )
		DumpPlcText( pWwFib->fcPlcfHdrtxbxTxt,
					 pWwFib->lcbPlcfHdrtxbxTxt,
					 pWwFib->ccpText + pWwFib->ccpFtn
						+ pWwFib->ccpHdr + pWwFib->ccpAtn + pWwFib->ccpEdn
						+ pWwFib->ccpTxbx,
					 "HeaderTextBoxes", pBase,
					 8 == pWwFib->nVersion ? 22 : 0, &DumpTxtStoryEntry );
	else
		*pOut << "No HeaderTextboxes" << endl1 << endl1;

}


static void DumpDrawObjects( const char* pNm, long nStart, long nLen,
							long nOffset )
{
	if( nStart && nLen )
	{
		WW8PLCFspecial aPLCF( &xTableStream, nStart, nLen,
								8 == pWwFib->nVersion ? 26 : 6 );
		*pOut << 'T' << hex6 << nStart << dec2 << ' ' << indent1 << begin1
			  << pNm << ", Len: " << nLen
			  << ", " << aPLCF.GetIMax() << " Elements" << endl1;

		for( sal_uInt16 i = 0; i < aPLCF.GetIMax(); ++i )
		{
			else
			{
				*pOut << " FC of DO: 0x" << *pFSPA++;
				*pOut << " ctcbx: " << dec << *(sal_uInt16*)pFSPA;
			}

			*pOut << endl1;
		}
		*pOut << end1;
	}
	else
		*pOut << "No ";
	*pOut << pNm << endl1 << endl1;
}

static void DumpTxtboxBrks( const char* pNm, long nStart, long nLen,
							long nOffset )
{
	if( nStart && nLen )
	{
		WW8PLCFspecial aPLCF( &xTableStream, nStart, nLen, 6 );
		*pOut << 'T' << hex6 << nStart << dec2 << ' ' << indent1 << begin1
			  << pNm << ", Len: " << nLen
			  << ", " << aPLCF.GetIMax() << " Elements" << endl1;

		for( sal_uInt16 i = 0; i < aPLCF.GetIMax(); ++i )
		{
			long nCp = aPLCF.GetPos( i );
			if( nCp >= LONG_MAX )
				break;

			sal_uInt16* pBKD = (sal_uInt16*)aPLCF.GetData( i );
			*pOut << indent2 << i << ".Cp: 0x" << hex << nCp + nOffset
				  << " itxbxs: 0x" << *pBKD++;
			*pOut << " dcpDepend: 0x" << *pBKD++;
			*pOut << " flags: 0x" << hex << *pBKD << dec << endl1;
		}
		*pOut << end2;
	}
	else
		*pOut << "No ";
	*pOut << pNm << endl1 << endl1;
}

static void DumpFdoa( WW8ScannerBase* pBase )
{
	long nOffset = pWwFib->ccpText + pWwFib->ccpFtn
						+ pWwFib->ccpHdr + pWwFib->ccpAtn + pWwFib->ccpEdn;

	if( 8 == pWwFib->nVersion )
	{
		DumpDrawObjects( "DrawObjects in Maintext",
							pWwFib->fcPlcfspaMom, pWwFib->lcbPlcfspaMom,
							/*nOffset*/0 );
		// PLCF fuer TextBox-Break-Deskriptoren im Maintext
		DumpTxtboxBrks( "TextBox-Break-Desk. im Maintext",
						pWwFib->fcPlcftxbxBkd, pWwFib->lcbPlcftxbxBkd,
						nOffset );
	}
	else
		DumpDrawObjects( "DrawObjects in Maintext",
							pWwFib->fcPlcfdoaMom, pWwFib->lcbPlcfdoaMom,
							/*nOffset*/0 );

	nOffset += pWwFib->ccpHdrTxbx;

	if( 8 == pWwFib->nVersion )
	{
		DumpDrawObjects( "DrawObjects in Head/Foot",
					pWwFib->fcPlcfspaHdr, pWwFib->lcbPlcfspaHdr,
					/*nOffset*/0 );
		// PLCF fuer TextBox-Break-Deskriptoren im Header-/Footer-Bereich
		DumpTxtboxBrks( "TextBox-Break-Desk. im Head/Foot",
						pWwFib->fcPlcfHdrtxbxBkd, pWwFib->lcbPlcfHdrtxbxBkd,
						nOffset );
	}
	else
		DumpDrawObjects( "DrawObjects in Head/Foot",
					pWwFib->fcPlcfdoaHdr, pWwFib->lcbPlcfdoaHdr,
					/*nOffset*/0 );
}


const char* _GetShapeTypeNm( sal_uInt16 nId )
{
	const char* aNmArr[ 202 + 2 + 1 ] = {
/*   0*/	"NotPrimitive","Rectangle","RoundRectangle","Ellipse","Diamond","IsocelesTriangle","RightTriangle","Parallelogram","Trapezoid","Hexagon",
/*  10*/	"Octagon","Plus","Star","Arrow","ThickArrow","HomePlate","Cube","Balloon","Seal","Arc",
/*  20*/	"Line","Plaque","Can","Donut","TextSimple","TextOctagon","TextHexagon","TextCurve","TextWave","TextRing",
/*  30*/	"TextOnCurve","TextOnRing","StraightConnector1","BentConnector2","BentConnector3","BentConnector4","BentConnector5","CurvedConnector2","CurvedConnector3","CurvedConnector4",
/*  40*/	"CurvedConnector5","Callout1","Callout2","Callout3","AccentCallout1","AccentCallout2","AccentCallout3","BorderCallout1","BorderCallout2","BorderCallout3",
/*  50*/	"AccentBorderCallout1","AccentBorderCallout2","AccentBorderCallout3","Ribbon","Ribbon2","Chevron","Pentagon","NoSmoking","Seal8","Seal16",
/*  60*/	"Seal32","WedgeRectCallout","WedgeRRectCallout","WedgeEllipseCallout","Wave","FoldedCorner","LeftArrow","DownArrow","UpArrow","LeftRightArrow",
/*  70*/	"UpDownArrow","IrregularSeal1","IrregularSeal2","LightningBolt","Heart","PictureFrame","QuadArrow","LeftArrowCallout","RightArrowCallout","UpArrowCallout",
/*  80*/	"DownArrowCallout","LeftRightArrowCallout","UpDownArrowCallout","QuadArrowCallout","Bevel","LeftBracket","RightBracket","LeftBrace","RightBrace","LeftUpArrow",
/*  90*/	"BentUpArrow","BentArrow","Seal24","StripedRightArrow","NotchedRightArrow","BlockArc","SmileyFace","VerticalScroll","HorizontalScroll","CircularArrow",
/* 100*/	"NotchedCircularArrow","UturnArrow","CurvedRightArrow","CurvedLeftArrow","CurvedUpArrow","CurvedDownArrow","CloudCallout","EllipseRibbon","EllipseRibbon2","FlowChartProcess",
/* 110*/	"FlowChartDecision","FlowChartInputOutput","FlowChartPredefinedProcess","FlowChartInternalStorage","FlowChartDocument","FlowChartMultidocument","FlowChartTerminator","FlowChartPreparation","FlowChartManualInput","FlowChartManualOperation",
/* 120*/	"FlowChartConnector","FlowChartPunchedCard","FlowChartPunchedTape","FlowChartSummingJunction","FlowChartOr","FlowChartCollate","FlowChartSort","FlowChartExtract","FlowChartMerge","FlowChartOfflineStorage",
/* 130*/	"FlowChartOnlineStorage","FlowChartMagneticTape","FlowChartMagneticDisk","FlowChartMagneticDrum","FlowChartDisplay","FlowChartDelay","TextPlainText","TextStop","TextTriangle","TextTriangleInverted",
/* 140*/	"TextChevron","TextChevronInverted","TextRingInside","TextRingOutside","TextArchUpCurve","TextArchDownCurve","TextCircleCurve","TextButtonCurve","TextArchUpPour","TextArchDownPour",
/* 150*/	"TextCirclePour","TextButtonPour","TextCurveUp","TextCurveDown","TextCascadeUp","TextCascadeDown","TextWave1","TextWave2","TextWave3","TextWave4",
/* 160*/	"TextInflate","TextDeflate","TextInflateBottom","TextDeflateBottom","TextInflateTop","TextDeflateTop","TextDeflateInflate","TextDeflateInflateDeflate","TextFadeRight","TextFadeLeft",
/* 170*/	"TextFadeUp","TextFadeDown","TextSlantUp","TextSlantDown","TextCanUp","TextCanDown","FlowChartAlternateProcess","FlowChartOffpageConnector","Callout90","AccentCallout90",
/* 180*/	"BorderCallout90","AccentBorderCallout90","LeftRightUpArrow","Sun","Moon","BracketPair","BracePair","Seal4","DoubleWave","ActionButtonBlank",
/* 190*/	"ActionButtonHome","ActionButtonHelp","ActionButtonInformation","ActionButtonForwardNext","ActionButtonBackPrevious","ActionButtonEnd","ActionButtonBeginning","ActionButtonReturn","ActionButtonDocument","ActionButtonSound",
/* 200*/	"ActionButtonMovie","HostControl","TextBox","Nil", "???"
	};
	if( 203 < nId )
		nId = 204;
	return aNmArr[ nId ];
}




void DumpEscherRecs( sal_uLong nPos, sal_uInt32 nLength )
{
	begin( *pOut, *xTableStream ) << endl1;

	sal_uInt16 nOldFbt = 0;
	sal_uLong nReadLen = 0;
	while( nReadLen < nLength )
	{
		sal_uInt8 nVer;
		sal_uInt16 nInst, nFbt;
		sal_uInt32 nRecLen;

		if( !::ReadEsherRec( *xTableStream, nVer, nInst, nFbt, nRecLen ))
			break;

		if( (0xf000 > nFbt) )//|| (0xf122 < nFbt) )
		{
			xTableStream->Seek( nPos + nReadLen );
			unsigned char c;
			*xTableStream >> c;

			++nReadLen;
			if(    ( !::ReadEsherRec( *xTableStream, nVer, nInst, nFbt, nRecLen ) )
				|| ( 0xf000 > nFbt )
				//|| ( 0xf122 < nFbt )
				)
				break;

		case 0xF000:
		case 0xF001:	//ESCHER_BstoreContainer
		case 0xF002:
		case 0xF003:
		case 0xF004:
			DumpEscherRecs( nPos + nReadLen, nRecLen );
			break;
		}

		nReadLen += nRecLen;
		xTableStream->Seek( nPos + nReadLen );
		nOldFbt = nFbt;
	}
	end( *pOut, *xTableStream ) << endl1;
}


void DumpDrawing()
{
	if( pWwFib->lcbDggInfo )
	{
		sal_uLong nOldPos = xTableStream->Tell(), nReadLen = 0;
		xTableStream->Seek( pWwFib->fcDggInfo );

		*pOut << endl << hex6 << pWwFib->fcDggInfo << dec2 <<  ' ' << indent1
			  << begin1 << "Escher (DggInfo): Len: " << pWwFib->lcbDggInfo
			  << endl1;

		::DumpEscherRecs( pWwFib->fcDggInfo, (sal_uLong)pWwFib->lcbDggInfo );

		end( *pOut, *xTableStream ) << endl1 << endl1;
		xTableStream->Seek( nOldPos );
	}
	short cbUPX;
	sal_Bool bEmpty;


	if( nLen <= 0 ){
		indent( *pOut, *xTableStream );
		*pOut << "very empty UPX." << ((bPAP) ? "papx " : "chpx ");
		*pOut << "Len:" << nLen << endl1;
		return nLen;
	}

	nLen -= WW8SkipOdd( &xTableStream );
	indent( *pOut, *xTableStream );

	xTableStream->Read( &cbUPX, 2 );
	nLen-=	2;

	if ( cbUPX > nLen )
	{
		*pOut << "!cbUPX auf nLen verkleinert! ";
		cbUPX = nLen;
	}

	bEmpty = ( cbUPX <= 0 ) || ( bPAP && ( cbUPX <= 2 ) );

	if ( bEmpty )
		*pOut << "empty ";
	else
		*pOut << begin1;

	*pOut << "UPX." << ((bPAP) ? "papx " : "chpx ");
	*pOut << "Len:" << nLen << " cbUPX:" << cbUPX << ' ';

	if( bPAP )
	{
		sal_uInt16 id;

		xTableStream->Read( &id, 2 );
		cbUPX-=  2;
		nLen-=	2;
		*pOut << "ID:" << id;
	}

	*pOut << endl1;

	sal_uLong nPos = xTableStream->Tell();				// falls etwas falsch interpretiert
										// wird, gehts danach wieder richtig
	DumpSprms( nVersion, *xTableStream, cbUPX );

	if ( xTableStream->Tell() != nPos + cbUPX ){
		*pOut << "!Um " << xTableStream->Tell() - nPos + cbUPX
			 << " Bytes falsch positioniert!" << endl1;
		xTableStream->Seek( nPos+cbUPX );
	}

	nLen -= cbUPX;

	if ( !bEmpty )
		end( *pOut, *xTableStream ) << "UPX." << ((bPAP) ? "papx " : "chpx ") << endl1;

	return nLen;
}



//-----------------------------------------
//				Styles
//-----------------------------------------

void DStyle::Dump1Style( sal_uInt16 nNr )
{
	short nSkip, cbStd;
	String aStr;
	char c;
	indent( *pOut, *xTableStream );

	WW8_STD* pStd = Read1Style( nSkip, &aStr, &cbStd ); // lese Style

	if ( aStr.Len() )										// echter Style
	{
		*pOut << begin1;
		switch ( pStd->sgc ){
		case 1:  c = 'P'; break;
		case 2:  c = 'C'; break;
		default: c = '?'; break;
		}
		*pOut << c << "-Style Nr:" << nNr << ' ';
		*pOut << "ID:"; PrintStyleId( pStd->sti );
		*pOut << "BasedOn:"; PrintStyleId( pStd->istdBase );
		ByteString sName( aStr, RTL_TEXTENCODING_MS_1252 );
		*pOut << "Next:" << pStd->istdNext << " Name:\"" << sName.GetBuffer() << "\"";
		*pOut << endl1 << "                       ";
		*pOut << "cbStd:" << cbStd << ' ';
		*pOut << "empty Slot Nr:" << nNr << endl1;
	}

	long nPos = xTableStream->Tell();				// falls etwas falsch interpretiert
										// wird, gehts danach wieder richtig

	if( pStd && ( pStd->sgc == 1 || pStd->sgc == 2 ) )
		DumpStyleGrupx( nVersion, nSkip, pStd->sgc == 1 );

	if ( aStr.Len() ) 								// echter Style
		end( *pOut, *xTableStream ) << c << "-Style" << endl1;

	xTableStream->Seek( nPos+nSkip );

	DELETEZ( pStd );
}

void DStyle::Dump()
{
	*pOut << hex6 << nStyleStart << ' ' << dec2 << indent1;

	*pOut << begin1 	  << cstd << " Styles, ";
	*pOut << "Base:"      << cbSTDBaseInFile;
	*pOut << ", Written:" << (fStdStylenamesWritten) ? 'T' : 'F';
	*pOut << ", MaxSti:"  << stiMaxWhenSaved;
	*pOut << ", MaxFix:"  << istdMaxFixedWhenSaved;
	*pOut << ", BuildIn:" << nVerBuiltInNamesWhenSaved;
	*pOut << ", StdFnt:"  << ftcStandardChpStsh << endl1;

	sal_uInt16 i;
	for( i=0; i<cstd; i++ )
		Dump1Style( i );

	end( *pOut, *xTableStream ) << "Styles" << endl1 << endl1;
}

//-----------------------------------------
//				Main
//-----------------------------------------

//char cName [266];
//char cOutName [266];



